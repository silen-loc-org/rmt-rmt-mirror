object Cfg {
    val name = "cfg"
    val size = 3
    fun show(): String = name + size
}

fun main() {
    println(Cfg.show())
    println(Cfg.name)
}
