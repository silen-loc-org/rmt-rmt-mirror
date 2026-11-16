sealed interface Mode
object Memory : Mode
object Stream : Mode

fun pick(mode: Mode): Int = when (mode) {
    Memory -> 1
    Stream -> 2
}

fun pick2(mode: Mode): String {
    val x = when (mode) {
        Memory -> "m"
        else -> "other"
    }
    return x
}

fun main() {
    println(pick(Memory))
    println(pick2(Stream))
}
