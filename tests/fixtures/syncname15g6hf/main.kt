class Store {
    private val items = mutableListOf<String>()

    @Synchronized
    fun add(s: String) {
        items.add(s)
    }

    @Synchronized
    fun size(): Int = items.size
}

fun main() {
    val s = Store()
    s.add("ab")
    println(s.size())
}
