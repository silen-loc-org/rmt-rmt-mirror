import kotlin.properties.Delegates
class O1 {
    var v: Int by Delegates.observable(0) { _, old, new ->
        "rev $old".length
    }
}
class O2 {
    var v: Int by Delegates.observable(0) { _, old, new ->
        println("x $old $new")
    }
}
class O3 {
    var v: Int by Delegates.observable(0) { _, old, new -> println(old) }
}
class O4 {
    var v: Int by Delegates.observable(0) { _, old, new -> "rev $old".length }
}
class O5 {
    var v: Int by Delegates.observable(0) { _, old, new ->
        println(old)
        println(new)
    }
}
class O6 {
    var v: Int by Delegates.observable(0) { _, old, new ->
        println(old)
        old.toString().length
    }
}
class O7 {
    var v: Int by Delegates.observable(0) { _, old, new ->
        println(old)
        println(new)
        println("z")
    }
}
class O8 {
    var v: Int by Delegates.observable(0) { _, old, new ->
        "rev" +
        old
    }
}
class O9 {
    var v: Int by Delegates.vetoable(0) { _, old, new ->
        new < 5
    }
}
class O10 {
    var v: Int by Delegates.vetoable(0) { _, old, new ->
        println(old)
        new < 5
    }
}
class O11 {
    var v: Int by Delegates.vetoable(0) { _, old, new -> new < 5 }
}
class O12 {
    var v: Int by Delegates.observable(0) { _, old, new -> println(old); println(new) }
}
fun main() { val o = O1(); o.v = 1 }
