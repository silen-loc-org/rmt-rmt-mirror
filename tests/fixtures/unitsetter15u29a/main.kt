class C {
    var x: Int = 0
        set(v) = Unit
    var y: Int = 0
        set(v) = println(v)
    var s: String = ""
        set(v) = println("set " + v)
}

var top: Int = 0
    set(v) = Unit

fun main() {
    val c = C()
    c.x = 5
    c.y = 7
    c.s = "a"
    println(c.x)
    println(c.y)
    println(c.s)
    top = 3
    println(top)
}
