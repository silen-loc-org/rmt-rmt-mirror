class Box {
    var y = 4
        get() = field * 2

    fun show() = y + 1
}

fun main() {
    println(Box().show())
}
