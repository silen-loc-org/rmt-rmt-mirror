class Box {
    companion object {
        var String.tags: List<String>
            get() = listOf(this)
            set(value) { println(value.size) }

        var Map<String, Int>.total: Int
            get() = values.sum()
            set(value) { println(value) }

        fun run(): Int {
            val m = mapOf("x" to 1)
            m.total = 5
            "a".tags = listOf("p")
            m.total += 2
            return m.total
        }
    }

    fun go(): Int {
        val m = mapOf("q" to 3)
        m.total = 7
        return m.total
    }
}

fun main() {
    println(Box.run())
    println(Box().go())
}
