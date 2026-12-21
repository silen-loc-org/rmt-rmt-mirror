class Box {
    companion object {
        var List<String>.lastOr: String
            get() = this[size - 1]
            set(value) { println(value) }

        fun run(): String {
            val l = listOf("a", "b")
            l.lastOr = "x"
            return l.lastOr
        }
    }

    fun go(): String {
        val l = listOf("a")
        l.lastOr = "y"
        return l.lastOr
    }
}

fun main() {
    println(Box.run())
    println(Box().go())
}
