class InitOrder {
    val a = "a".also { println("init a") }
    init { println("init block") }
    val b = "b".also { println("init b") }
}

class OneLine { val a = "a".also { println("one a") }; init { println("one block") }; val b = "b".also { println("one b") } }

class Several {
    init { println("several 1") }
    val s1 = "s1".also { println("several s1") }
    init { println("several 2") }
    init { println("several 3") }
    val s2 = "s2".also { println("several s2") }
}

class Gap {
    val p: Int
    init { p = 1; println("gap init $p") }
    val q = "q"
    init { println("gap second $q") }
}

class Ctor(val x: Int) {
    init { println("ctor $x") }
    val y = x * 2
}

class Secondary(val s: String) {
    init { println("sec primary $s") }
    constructor(n: Int) : this("n$n") { println("sec body $n") }
    val z = "z".also { println("sec z") }
}

class Late {
    lateinit var l: String
    init { println("late init") }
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
    }
}

val top1 = "top1".also { println("top1") }
fun helper() = "helper"
val top2 = "top2".also { println("top2 ${helper()}") }

fun main() {
    InitOrder()
    println("--")
    OneLine()
    println("--")
    Several()
    println("--")
    Gap()
    println("--")
    Ctor(4)
    println("--")
    Secondary(3)
    println("--")
    Secondary("x")
    println("--")
    Late()
    println("--")
    println(Obj.o1)
    println("--")
    println(WithCompanion.c1)
    println("--")
    println(top1 + top2)
}
