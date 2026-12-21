// Protected and public setters written on their own line, a subclass and a sub-subclass assigning an inherited
// protected var, and a top-level var with an explicit public setter.
open class Base {
    var prot: Int = 2
        protected set

    fun reset() {
        prot = 0
    }
}

open class Sub : Base() {
    fun bump() {
        prot = prot + 5
        println("sub $prot")
    }
}

class Sub2 : Sub() {
    fun twice() {
        prot = 7
        this.prot = prot * 2
        println("sub2 $prot")
    }
}

open class Pub {
    var x: Int = 1
        public set
}

var top: Int = 4
    public set

fun main() {
    val s = Sub2()
    s.bump()
    s.twice()
    s.reset()
    println("after reset")
    val p = Pub()
    p.x = 9
    println(p.x)
    top = top + 1
    println(top)
}
