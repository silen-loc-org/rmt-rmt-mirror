var x = 3
    get() {
        return field * 2
    }

class Box {
    val y = 4
        get() {
            return field + 1
        }
}

fun main() {
    println(x)
    println(Box().y)
}
