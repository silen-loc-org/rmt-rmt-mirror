package p

fun and(self: (String) -> Unit, next: (String) -> Unit): (String) -> Unit = { s: String -> s.also(self).also(next) }
