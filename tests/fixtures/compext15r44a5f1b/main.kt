class Box {
    companion object {
        val Map<String, Int>.total: Int get() = values.sum()

        val List<*>.count2: Int get() = size + 1

        fun run(): Int {
            val m = mapOf("x" to 1, "y" to 2)
            val l = listOf<Any?>(1, 2)
            return m.total + l.count2
        }
    }

    fun go(): Int = mapOf("q" to 5).total
}

fun main() {
    println(Box.run())
    println(Box().go())
}
