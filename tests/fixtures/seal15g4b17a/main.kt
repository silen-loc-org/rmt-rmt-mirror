sealed class Mode {
    object Memory : Mode()

    object Stream : Mode()
}

fun main() {
    val m: Mode = Mode.Memory
    println(m)
}
