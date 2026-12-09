object Config {
    lateinit var name: String

    fun set(v: String) {
        name = v
    }

    fun read(): String = name
}

fun main() {
    Config.set("a")
    println(Config.read())
    println(Config.name)
}
