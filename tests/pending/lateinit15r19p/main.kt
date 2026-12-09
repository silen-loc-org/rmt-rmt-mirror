class Holder {
    lateinit var name: String

    fun set(v: String) {
        name = v
    }

    fun known(): Boolean = ::name.isInitialized
}

fun main() {
    val h = Holder()
    h.set("a")
    println(h.known())
}
