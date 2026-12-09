// A postfix statement of a numeric kind that is not the last statement of an inlined lambda: no temporary
// (`x++` is a load, an add and a store), and the last one's old value is loaded and popped for a wide kind.
fun longPost() {
    var x = 1L
    run { x++; x++ }
    println(x)
}

fun floatPost() {
    var x = 1.5f
    var y = 1
    run { x++; y++ }
    println(x)
    println(y)
}

fun shortPost() {
    var x = 2
    var s: Short = 1
    run { s++; x = x + 1; s++ }
    println(s)
}

fun doubleDouble() {
    var x = 1.5
    run { x++; x-- }
    println(x)
}

fun doubleTail() {
    var x = 1.5
    run { x++ }
    println(x)
}

fun longPrefixTail() {
    var x = 1L
    run { ++x }
    println(x)
}

fun floatTail() {
    var x = 1.5f
    run { x++ }
    println(x)
}

fun main() {
    longPost()
    floatPost()
    shortPost()
    doubleDouble()
    doubleTail()
    longPrefixTail()
    floatTail()
}
