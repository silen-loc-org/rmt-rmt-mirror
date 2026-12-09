class A {
    var f = 2
    fun g1(): Int {
        val r = run { f + 1 }
        return r * 2
    }
    fun g2(): Int = this.run { f + 1 }
    fun g3(): Int = with(this) { f }
    fun g4(): A = apply { f = 2 }
    fun g5(): A = also { it.f }
    fun g6(): Int = let { it.f }
}

open class B {
    var f = 2
    fun g1(): Int {
        val r = run { f + 1 }
        return r * 2
    }
    fun g2(): Int = this.run { f + 1 }
    fun g3(): Int = with(this) { f }
    fun g4(): B = apply { f = 2 }
    fun g5(): B = also { it.f }
    fun g6(): Int = let { it.f }
}

data class C(val f: Int) {
    fun g1(): Int {
        val r = run { f + 1 }
        return r * 2
    }
    fun g2(): Int = this.run { f + 1 }
    fun g3(): Int = with(this) { f }
    fun g4(): C = apply { }
    fun g5(): C = also { it.f }
    fun g6(): Int = let { it.f }
}

fun main() {
    println(A().g1())
    println(A().g2())
    println(A().g3())
    println(A().g4().f)
    println(A().g5().f)
    println(A().g6())
    println(B().g1())
    println(B().g2())
    println(B().g3())
    println(B().g4().f)
    println(B().g5().f)
    println(B().g6())
    println(C(1).g1())
    println(C(1).g2())
    println(C(1).g3())
    println(C(1).g4().f)
    println(C(1).g5().f)
    println(C(1).g6())
}
