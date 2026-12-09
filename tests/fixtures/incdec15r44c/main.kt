fun postfixValue(): Int {
    var x = 3
    val y = run { x++ }
    println(y)
    println(x)
    return y
}

fun prefixValue(): Int {
    var x = 3
    val y = run { ++x }
    return y + x
}

fun statementTail() {
    var x = 3
    run { x++ }
    println(x)
}

fun statementPrefix() {
    var x = 3
    run { ++x }
    println(x)
}

fun twoStatements(): Int {
    var a = 1
    var b = 2
    run { a++; b++ }
    return a + b
}

fun counter(): () -> Int {
    var c = 0
    return { ++c }
}

fun captured(): Int {
    var c = 0
    val f = { c++ }
    f()
    return c
}

fun main() {
    println(postfixValue())
    println(prefixValue())
    statementTail()
    statementPrefix()
    println(twoStatements())
    val k = counter()
    k()
    println(k())
    println(captured())
}
