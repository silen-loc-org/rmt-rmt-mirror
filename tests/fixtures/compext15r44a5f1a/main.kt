class Box {
    companion object {
        val List<String>.first2: String get() = this[0]

        fun run(): String = listOf("a", "b").first2
    }

    fun go(): String = listOf("a").first2
}

fun main() {
    println(Box.run())
    println(Box().go())
}
