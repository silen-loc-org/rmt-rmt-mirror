var x = 0
    set(v) = println("set $v")

class Box {
    var y = 0
        set(v) = println("box $v")

    fun bump() {
        y = 4
    }
}

fun main() {
    x = 5
    val b = Box()
    b.y = 2
    b.bump()
    println(x)
}
