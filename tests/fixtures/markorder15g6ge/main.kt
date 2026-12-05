class Types private constructor(val m: Map<String, Int>) {
    companion object {
        operator fun invoke(): Types = standard

        private val standard: Types by lazy { Types(load()) }

        private fun load(): Map<String, Int> = mapOf("a" to 1)
    }
}

fun main() {
    println(Types().m)
}
