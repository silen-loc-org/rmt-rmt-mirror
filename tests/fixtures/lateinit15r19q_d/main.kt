private lateinit var hidden: String

class Reader {
    fun read(): String = hidden

    fun write(v: String) {
        hidden = v
    }
}

fun main() {
    val r = Reader()
    r.write("h")
    println(r.read())
}
