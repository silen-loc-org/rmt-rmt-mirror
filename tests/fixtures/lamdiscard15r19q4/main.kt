fun takeInt(g: () -> Int): Int {
    g()
    return 1
}

class Holder {
    val prop: () -> Int = { 7 }
    fun run() {
        prop()
    }
}

fun main() {
    val f = { 5 }
    f()
    val l = { 6L }
    l()
    val b = { true }
    b()
    val s = { "x" }
    s()
    val u = { }
    u()
    f.invoke()
    takeInt(f)
    takeInt { 8 }
    val h = { x: Int -> x + 1 }
    h(1)
    val x = f()
    println(f())
    println(x)
    Holder().run()
}
