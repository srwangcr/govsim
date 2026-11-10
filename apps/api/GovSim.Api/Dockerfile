FROM mcr.microsoft.com/dotnet/sdk:8.0 AS build
WORKDIR /src

COPY apps/api/GovSim.Api/GovSim.Api.csproj apps/api/GovSim.Api/
RUN dotnet restore apps/api/GovSim.Api/GovSim.Api.csproj

COPY apps/api/GovSim.Api apps/api/GovSim.Api
RUN dotnet publish apps/api/GovSim.Api/GovSim.Api.csproj \
    --configuration Release \
    --output /app \
    /p:UseAppHost=false

FROM mcr.microsoft.com/dotnet/aspnet:8.0 AS runtime
WORKDIR /app
COPY --from=build /app .

ENV ASPNETCORE_URLS=http://+:8080 \
    DOTNET_EnableDiagnostics=0
EXPOSE 8080
USER app
ENTRYPOINT ["dotnet", "GovSim.Api.dll"]
