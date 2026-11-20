class Store private constructor(private val map: Map<String, Int>) {
    fun size(): Int = map.size

    fun loaded(): Int = Companion.load().size

    companion object {
        private fun load(): Map<String, Int> = mapOf("a" to 1)
        fun make(): Store = Store(load())
        fun sized(store: Store): Int = store.map.size
    }
}

fun main() {
    println(Store.make().size())
    println(Store.make().loaded())
}
