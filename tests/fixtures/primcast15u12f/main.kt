fun f1(a: Any) {
    println(a as Int)
}

fun f2(a: Any) {
    println(a as Long)
}

fun f3(a: Any) {
    println(a as Double)
}

fun f4(a: Any) {
    println(a as Char)
}

fun f5(a: Any) {
    println(a as Boolean)
}

fun f6(a: Any?, b: Int?) {
    println(a as Int)
    println(b as Int)
}

fun f7(a: Any) {
    println(a as Short)
}

fun main() {
    f1(3)
    f2(4L)
    f3(2.5)
    f4('c')
    f5(true)
    f6(3, 4)
    f7(5.toShort())
    var x: Int? = null
    x = 5
    println(x as Int)
    var c: Char? = null
    c = 'a'
    println(c as Char)
    var b: Boolean? = null
    b = true
    println(b as Boolean)
}
