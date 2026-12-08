inline fun <reified T : Enum<T>> ev(flag: Boolean = true): (String) -> T = ::enumValueOf
