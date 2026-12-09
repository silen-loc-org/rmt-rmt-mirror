package p

inline fun inl(crossinline fn: (String) -> String): (String) -> String = { s -> fn(s) }

fun useIt(): String = inl { it + "x" }("a")
