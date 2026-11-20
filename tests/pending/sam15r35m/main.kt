fun interface Handler {
    operator fun invoke(request: String): String
}

fun interface Filter {
    operator fun invoke(next: Handler): Handler
}

fun make(prefix: String): Filter = Filter { next ->
    val tag = prefix + "!"
    return@Filter { request -> tag + next(request) }
}

fun main() {
    val handler = Handler { it.uppercase() }
    println(make("x")(handler)("abc"))
}
