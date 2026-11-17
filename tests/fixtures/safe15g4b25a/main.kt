class Cookie {
    companion object {
        fun pick(text: String?): Int? = text?.parseX()

        private fun String.parseX(): Int? = null
    }
}

fun main(args: Array<String>) {
    println(Cookie.pick("a"))
}
