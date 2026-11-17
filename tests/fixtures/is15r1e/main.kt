interface Body {
    val size: Int
}

class Plain(override val size: Int) : Body

fun notBody(other: Any?): Boolean = other !is Body?

fun isBody(other: Any?): String =
    when {
        other is Body? -> "body"
        else -> "other"
    }

fun main(args: Array<String>) {
    println(notBody(Plain(1)))
    println(isBody(null))
}
