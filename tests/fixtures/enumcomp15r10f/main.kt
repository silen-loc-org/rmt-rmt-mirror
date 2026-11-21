enum class Os {
    Mac, Linux;

    companion object {
        fun detect(name: String) = when {
            name.startsWith("Mac") -> Mac
            else -> Linux
        }
    }
}

fun main() {
    println(Os.detect("Mac OS"))
    println(Os.detect("x").ordinal)
}
