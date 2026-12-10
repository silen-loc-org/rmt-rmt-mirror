fun make(n: Int): String = "v$n"

fun maybe(flag: Boolean): String {
    lateinit var s: String
    if (flag) s = "yes"
    return s
}

fun bothConst(flag: Boolean): Int {
    lateinit var x: String
    x = "a"
    if (flag) x = "b"
    return x.length
}

fun lastCall(n: Int): Int {
    lateinit var x: String
    x = "a"
    x = make(n)
    return x.length
}

fun branchCall(flag: Boolean, n: Int): Int {
    lateinit var x: String
    if (flag) x = "a" else x = make(n)
    return x.length
}

fun ifValue(flag: Boolean): Int {
    lateinit var x: String
    x = if (flag) "a" else "bb"
    return x.length
}

fun anyConst(): Any {
    lateinit var x: Any
    x = 5
    return x
}

fun neverSet(): Int {
    lateinit var x: String
    return x.length
}

fun constLoop(n: Int): Int {
    lateinit var x: String
    x = "a"
    var total = 0
    for (i in 0 until n) total += x.length
    return total
}

fun throwBranch(flag: Boolean): Int {
    lateinit var x: String
    if (flag) return 0
    x = "q"
    return x.length
}

fun template(): String {
    lateinit var x: String
    x = "q"
    return "$x!"
}

fun printed(flag: Boolean) {
    lateinit var x: String
    if (flag) x = "p"
    println(x)
    lateinit var y: String
    y = "r"
    println(y)
}

fun main() {
    printed(true)
    try {
        printed(false)
    } catch (e: UninitializedPropertyAccessException) {
        println(e.message)
    }
    println(maybe(true))
    println(bothConst(false))
    println(lastCall(3))
    println(branchCall(false, 4))
    println(ifValue(true))
    println(anyConst())
    println(constLoop(3))
    println(throwBranch(false))
    println(template())
    try {
        println(neverSet())
    } catch (e: UninitializedPropertyAccessException) {
        println(e.message)
    }
    try {
        println(maybe(false))
    } catch (e: UninitializedPropertyAccessException) {
        println(e.message)
    }
}
