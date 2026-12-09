// Increments of a captured `var` (`Ref` cell) in every form: a prefix statement, postfix and prefix values,
// and the kinds `Long`, `Char`, `Double`, `Float`, `Byte`, `Short`.
fun intCell() {
    var c = 1
    val g = { println(c) }
    ++c
    println(c++)
    println(++c)
    val y = ++c
    val z = c++
    g()
    println(y + z)
}

fun intStatements() {
    var c = 1
    val g = { println(c) }
    ++c
    g()
}

fun longCell() {
    var l = 1L
    val g = { println(l) }
    l++
    println(l++)
    println(++l)
    val y = ++l
    val z = l++
    ++l
    g()
    println(y + z)
}

fun charCell() {
    var c = 'a'
    val g = { println(c) }
    c++
    println(c++)
    println(++c)
    g()
}

fun doubleCell() {
    var d = 1.5
    val g = { println(d) }
    d++
    println(d--)
    --d
    val y = d++
    g()
    println(y)
}

fun floatCell() {
    var d = 1.5f
    val g = { println(d) }
    d--
    println(d++)
    g()
}

fun byteShortCell() {
    var d: Byte = 1
    val g = { println(d) }
    d++
    println(d++)
    val s: Short = 3
    var t = s
    t++
    g()
    println(t)
}

fun main() {
    intCell()
    intStatements()
    longCell()
    charCell()
    doubleCell()
    floatCell()
    byteShortCell()
}
