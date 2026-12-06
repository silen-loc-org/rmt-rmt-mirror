interface Store {
    fun size(): Int
}

fun make(max: Int): Store = object : Store {
    private val inner = object {
        val n = max
    }

    override fun size() = inner.n
}

class Keys {
    private val storage = mutableMapOf<Pair<String, Int>, String>()

    fun remove(uri: String) {
        storage.keys.removeIf { it.first == uri }
    }
}

fun main() {
    println(make(3).size())
    Keys().remove("a")
}
