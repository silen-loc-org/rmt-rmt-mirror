private enum class Mode {
    on,
    off;

    fun label(): String = name
}

private fun pick(m: Mode): String = m.label()

fun main() {
    println(pick(Mode.off))
}
