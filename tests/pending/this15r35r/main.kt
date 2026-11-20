typealias Handler = (String) -> String

fun interface Filter {
    operator fun invoke(next: Handler): Handler
}

object Auth {
    fun String.decorate(header: String): String = this + header

    operator fun invoke(header: String): Filter = Filter { next ->
        { req ->
            next(req.decorate(header))
        }
    }
}

fun main() {
    val f = Auth("!")
    println(f { it + "?" }("x"))
}
