class Box(val k: Int) {
    fun f(i: Int): Int = i + k
}

fun captured(): Int {
    var bx = Box(4)
    val run = { Array(3, bx::f) }
    val a = run()
    return a[2]
}

fun copied(): Int {
    var bx = Box(1)
    val reset = { bx = Box(10) }
    val run = { Array(3, bx::f) }
    val a = run()
    reset()
    val b = Array(3, bx::f)
    return a[0] * 100 + b[0]
}

fun direct(): Int {
    var bx = Box(5)
    val run = { bx.k }
    val a = Array(3, bx::f)
    return a[1] + run()
}

fun funcValue(): Int {
    var f: (Int) -> Int = { it * 3 }
    val run = { Array(3, f) }
    val a = run()
    f = { it + 100 }
    return a[2] * 1000 + run()[2]
}

fun main() {
    println(captured())
    println(copied())
    println(direct())
    println(funcValue())
}
