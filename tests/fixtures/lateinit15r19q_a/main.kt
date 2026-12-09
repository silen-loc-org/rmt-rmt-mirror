class Holder {
    private lateinit var name: String

    fun set(v: String) {
        name = v
    }

    fun read(): String = name
}

fun main() {
    val h = Holder()
    h.set("a")
    println(h.read())
}
