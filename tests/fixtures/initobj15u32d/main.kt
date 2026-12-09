object Obj {
    val o1 = "o1".also { println("obj o1") }
    init { println("obj init") }
    val o2 = "o2".also { println("obj o2") }
    init { println("obj last") }
}

class Holder {
    companion object {
        val c1 = "c1".also { println("comp c1") }
        init { println("comp last") }
    }
}

fun main() {
    println(Obj.o1 + Obj.o2)
    println(Holder.c1)
}
