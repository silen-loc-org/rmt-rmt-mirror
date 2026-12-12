import kotlin.properties.Delegates
class C1 {
    var v: Int by Delegates.observable(0) { _, o, n ->
        println(o)
        1
    }
}
class C2 {
    var v: Int by Delegates.observable(0) { _, o, n ->
        println(o)
        "x".length
    }
}
class C3 {
    var v: Int by Delegates.observable(0) { _, o, n ->
        println(o)
        1 + 2
    }
}
class C4 {
    var v: Int by Delegates.observable(0) { _, o, n ->
        println(o)
        "s"
    }
}
class C5 {
    var v: Int by Delegates.observable(0) { _, o, n ->
        println(o)
        true
    }
}
class V1 {
    var v: Int by Delegates.vetoable(0) { _, o, n ->
        println(o)
        true
    }
}
class V2 {
    var v: Int by Delegates.vetoable(0) { _, o, n ->
        println(o)
        "x".length > 0
    }
}
fun r3(x: Int) {
    run {
        println(x)
        println(x + 1)
    }
}
fun r4(x: Int) {
    run {
        println(x)
        x + 1
    }
}
fun f1(xs: List<Int>) {
    xs.forEach {
        println(it)
        7
    }
}
fun f2(xs: List<Int>) {
    xs.forEach {
        println(it)
        "x".length
    }
}
fun f3(xs: List<Int>) {
    xs.forEach {
        println(it)
        println(it + 1)
    }
}
fun f4(xs: List<Int>) {
    xs.forEach {
        println(it)
        it + 1
    }
}
fun main() {
    val c = C1(); c.v = 1
    C2().v = 1; C3().v = 1; C4().v = 1; C5().v = 1
    V1().v = 1; V2().v = 1
    r3(1); r4(2); f1(listOf(1)); f2(listOf(2)); f3(listOf(3)); f4(listOf(4))
}
