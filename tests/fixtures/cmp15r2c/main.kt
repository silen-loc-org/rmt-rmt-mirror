interface Body {
    companion object {
        @JvmName("make")
        fun invoke(body: String, length: Int? = null): String = body + length

        fun invoke(body: Int): String = "n$body"

        @JvmName("show")
        fun invoke(body: Long, length: String?): String = "l$body$length"
    }
}

fun main() {
    println(Body.invoke("x"))
    println(Body.invoke("y", 2))
    println(Body.invoke(3))
    println(Body.invoke(4L, null))
}
