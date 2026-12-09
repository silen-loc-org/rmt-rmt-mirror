class Holder {
    lateinit var name: String

    fun set(v: String) {
        name = v
    }

    fun known(): Boolean = this::name.isInitialized
}

fun main() {
    val h = Holder()
    println(h.known())
    h.set("a")
    println(h.known())
}
