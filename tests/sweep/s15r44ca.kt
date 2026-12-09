fun counter(): () -> Int {
    var c = 0
    return { c++ }
}

fun prefixCounter(): () -> Int {
    var c = 10
    return { ++c }
}

fun twice(): Int {
    var n = 0
    val f = { ++n }
    f()
    return f() * 100 + n
}

fun inlineTail(): Int {
    var x = 5
    val a = run { x++ }
    val b = run { ++x }
    val c = run { x-- }
    return a * 1000 + b * 100 + c * 10 + x
}

fun statements() {
    var p = 1
    var q = 2
    run { p++; q++ }
    run { p++ }
    println(p * 10 + q)
}

fun main() {
    val a = counter()
    a()
    a()
    println(a())
    val b = prefixCounter()
    println(b())
    println(b())
    println(twice())
    println(inlineTail())
    statements()
}
