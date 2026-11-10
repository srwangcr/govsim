using GovSim.Api.Endpoints;
using GovSim.Api.Persistence;
using GovSim.Api.Validation;
using Microsoft.AspNetCore.Http.Json;
using Npgsql;

var builder = WebApplication.CreateBuilder(args);

builder.Services.Configure<JsonOptions>(options =>
{
    options.SerializerOptions.PropertyNamingPolicy = System.Text.Json.JsonNamingPolicy.CamelCase;
    options.SerializerOptions.DefaultIgnoreCondition =
        System.Text.Json.Serialization.JsonIgnoreCondition.WhenWritingNull;
    options.SerializerOptions.MaxDepth = 128;
});

builder.Services.ConfigureHttpJsonOptions(options =>
{
    options.SerializerOptions.PropertyNamingPolicy = System.Text.Json.JsonNamingPolicy.CamelCase;
    options.SerializerOptions.DefaultIgnoreCondition =
        System.Text.Json.Serialization.JsonIgnoreCondition.WhenWritingNull;
    options.SerializerOptions.MaxDepth = 128;
});

var postgres = builder.Configuration.GetConnectionString("Postgres")
    ?? throw new InvalidOperationException("ConnectionStrings:Postgres is required");
builder.Services.AddSingleton(_ => new NpgsqlDataSourceBuilder(postgres).Build());

var redis = builder.Configuration.GetConnectionString("Redis");
if (string.IsNullOrWhiteSpace(redis))
{
    builder.Services.AddDistributedMemoryCache();
}
else
{
    builder.Services.AddStackExchangeRedisCache(options =>
    {
        options.Configuration = redis;
        options.InstanceName = "govsim:";
    });
}

builder.Services.AddSingleton<CountryRepository>();
builder.Services.AddSingleton<PolicyRepository>();
builder.Services.AddSingleton<ScenarioRepository>();
builder.Services.AddSingleton<IJsonCache, JsonCache>();
builder.Services.AddSingleton<Checksum>();

builder.Services.AddSingleton<IValidationStrategy, SchemaStrategy>();
builder.Services.AddSingleton<IValidationStrategy, FiscalAnchorStrategy>();
builder.Services.AddSingleton<IValidationStrategy, RateRangeStrategy>();
builder.Services.AddSingleton<IValidationStrategy, TaxBracketStrategy>();
builder.Services.AddSingleton<IValidationStrategy, MacroConsistencyStrategy>();
builder.Services.AddSingleton<DocumentValidationPipeline>();

builder.Services.AddCors(options =>
{
    options.AddPolicy("web", policy =>
    {
        var origins = builder.Configuration.GetSection("Cors:AllowedOrigins").Get<string[]>()
            ?? ["http://localhost:5173"];
        policy.WithOrigins(origins).AllowAnyHeader().AllowAnyMethod();
    });
});

builder.Services.AddEndpointsApiExplorer();
builder.Services.AddSwaggerGen();

var app = builder.Build();

app.UseExceptionHandler(errorApp => errorApp.Run(async context =>
{
    var exception = context.Features.Get<Microsoft.AspNetCore.Diagnostics.IExceptionHandlerFeature>()?.Error;
    var status = exception switch
    {
        DocumentConflictException => StatusCodes.Status409Conflict,
        DocumentNotFoundException => StatusCodes.Status404NotFound,
        _ => StatusCodes.Status500InternalServerError,
    };

    context.Response.StatusCode = status;
    await context.Response.WriteAsJsonAsync(new
    {
        code = status == 500 ? "internal_error" : exception?.GetType().Name,
        message = status == 500 ? "Unexpected server error" : exception?.Message,
        traceId = context.TraceIdentifier,
    });
}));

app.UseCors("web");

if (app.Environment.IsDevelopment())
{
    app.UseSwagger();
    app.UseSwaggerUI();
}

app.MapHealthEndpoints();
app.MapCountryEndpoints();
app.MapPolicyEndpoints();
app.MapScenarioEndpoints();

app.Run();

public partial class Program;
