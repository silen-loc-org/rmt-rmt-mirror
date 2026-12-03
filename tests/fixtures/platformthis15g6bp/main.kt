fun detect() = with(System.getProperty("os.name")) {
    when {
        startsWith("Mac OS") -> 1
        startsWith("Windows") -> 2
        else -> 3
    }
}

fun local(): Boolean {
    val name = System.getProperty("os.name")
    return name.startsWith("Mac") || name.endsWith("x")
}

fun letIt() = System.getProperty("os.name").let { it.startsWith("Mac") }

fun runThis() = System.getProperty("os.name").run { length + trim().length }

fun main() {
    println(detect())
    println(local())
    println(letIt())
    println(runThis())
}
