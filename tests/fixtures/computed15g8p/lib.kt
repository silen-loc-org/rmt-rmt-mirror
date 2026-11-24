inline fun <reified T : Enum<T>> ev(): (String) -> T = ::enumValueOf
