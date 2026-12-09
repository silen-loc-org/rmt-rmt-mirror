// Companion object privates: private var counter, private const, private fun used by a public companion fun.
class Registry private constructor(val id: Int) {
    companion object {
        private var created = 0
        private const val LIMIT = 3
        private val names = arrayListOf<String>()

        fun make(name: String): Registry? {
            if (created >= LIMIT) return null
            created++
            names.add(name)
            return Registry(created * 10)
        }

        private fun summary(): String = names.joinToString("+") + "#" + created

        fun report(): String = summary()

        val limit: Int get() = LIMIT
    }

    fun label(): String = "R$id"

    fun doubled(): Int = id * 2
}

fun main() {
    val made = listOf("a", "b", "c", "d").map { Registry.make(it) }
    println(made.map { it?.label() })
    println(Registry.report())
    println(Registry.limit)
    println(made.filterNotNull().sumOf { it.doubled() })
}
