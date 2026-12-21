open class B2 {
    var x: Int = 2
        public set
}

open class B8 {
    var x: Int = 2
        protected set
    fun f() {
        x = 3
    }
}

open class Base {
    var prot: Int = 2
        protected set
}

open class Sub : Base() {
    fun go() {
        prot = 5
        println(prot)
    }
}

class Sub2 : Sub() {
    fun go2() {
        prot = 7
        this.prot = 8
    }
}

var t: Int = 2
    public set

fun main() {
    t = 3
    println(t)
    Sub().go()
    Sub2().go2()
    B2().x = 4
    B8().f()
}
