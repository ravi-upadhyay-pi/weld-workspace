def _use_persistent_workers() -> bool:
    value = read_root_config("build", "use_persistent_workers", None)
    return value == None or value.lower() in ("true", "1", "yes", "on")

def _cached_execution_platform_impl(ctx: AnalysisContext) -> list[Provider]:
    cfg = ConfigurationInfo(constraints = {}, values = {})
    name = ctx.label.raw_target()
    platform = ExecutionPlatformInfo(
        label = name,
        configuration = cfg,
        executor_config = CommandExecutorConfig(
            local_enabled = True,
            remote_enabled = False,
            remote_cache_enabled = True,
            allow_cache_uploads = True,
            use_persistent_workers = ctx.attrs.use_persistent_workers,
            use_windows_path_separators = host_info().os.is_windows,
        ),
    )
    return [
        DefaultInfo(),
        platform,
        PlatformInfo(label = str(name), configuration = cfg),
        ExecutionPlatformRegistrationInfo(platforms = [platform]),
    ]

cached_execution_platform = rule(
    impl = _cached_execution_platform_impl,
    attrs = {
        "use_persistent_workers": attrs.bool(default = _use_persistent_workers()),
    },
)
