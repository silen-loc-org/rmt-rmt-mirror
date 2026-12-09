// A `var` of a kind other than `Int`, `Long`, `Double` and a reference, captured by an inlined lambda that
// increments it: the zero store, its slot and the `Ref` cell's `InnerClasses` entry, as kotlinc has them.
fun charInline() {
    var c = 'a'
    run { c++ }
    println(c)
}

fun shortInline() {
    var s: Short = 1
    run { s++ }
    println(s)
}

fun byteInline() {
    var b: Byte = 1
    run { b-- }
    println(b)
}

fun floatInline() {
    var f = 0.0f
    var n = 0
    run { f = 2.0f; n++ }
    println(f)
    println(n)
}

fun floatIncrement() {
    var x = 1.5f
    run { x++; x++ }
    println(x)
}

fun main() {
    charInline()
    shortInline()
    byteInline()
    floatInline()
    floatIncrement()
}
