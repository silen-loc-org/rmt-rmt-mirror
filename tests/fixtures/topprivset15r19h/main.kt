var top: Int = 1
    private set

var name: String = "a"
    private set

fun bump() {
    top = top + 1
    name = "b"
}

fun main() {
    bump()
    top = 3
    println(top)
    println(name)
}
