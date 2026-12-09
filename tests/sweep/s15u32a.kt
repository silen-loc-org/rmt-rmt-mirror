// Row 15u32: initializers and `init` blocks run in declaration order (one line or several),
// in objects, companions and top-level properties too.
class One { val a = "a".also { println("one a") }; init { println("one block") }; val b = "b".also { println("one b") } }

class Several {
    init { println("several 1") }
    val s1 = "s1".also { println("several s1") }
    init { println("several 2") }
    init { println("several 3") }
    val s2 = "s2".also { println("several s2") }
}

class Param(val x: Int) {
    init { println("param $x") }
    val y = x * 2
    init { println("param y $y") }
}

class Second(val s: String) {
    init { println("second primary $s") }
    constructor(n: Int) : this("n$n") { println("second body $n") }
    val z = "z".also { println("second z") }
}

class Late {
    lateinit var l: String
    init { l = "late"; println("late init $l") }
    val m = "m".also { println("late m") }
}

object Obj {
    val o1 = "o1".also { println("obj o1") }
    init { println("obj init") }
    val o2 = "o2".also { println("obj o2") }
}

class WithCompanion {
    companion object {
        val c1 = "c1".also { println("comp c1") }
        init { println("comp init") }
        val c2 = "c2".also { println("comp c2") }
    }
}

val top1 = "top1".also { println("top1") }
fun helper() = "helper"
val top2 = "top2".also { println("top2 ${helper()}") }

fun main() {
    One()
    println("--")
    Several()
    println("--")
    Param(4)
    println("--")
    Second(3)
    Second("x")
    println("--")
    Late()
    println("--")
    println(Obj.o1)
    println("--")
    println(WithCompanion.c1 + WithCompanion.c2)
    println("--")
    println(top1 + top2)
}
