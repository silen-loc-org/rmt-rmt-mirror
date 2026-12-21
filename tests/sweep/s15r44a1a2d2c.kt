import kotlin.properties.Delegates

var Int.count: Int
    get() = this * 10
    set(v) {
        println("set $v")
    }

var Int.twice: Int by Delegates.observable(0) { _, old, new -> println("$old -> $new") }

private var Int.hidden: Int
    get() = this * 10
    set(v) {
        println("hset $v")
    }

private var Int.dhid: Int by Delegates.observable(0) { _, old, new -> println("$old -> $new") }

var top = 5

fun make(): Int {
    println("make")
    return 3
}

fun Int.bump(): Int {
    count++
    ++count
    count += 2
    val a = count++
    return a + count
}

class Holder {
    fun bump(s: Int): Int {
        s.hidden++
        val a = s.hidden++
        s.dhid++
        return a + ++s.hidden + s.dhid
    }
}

class K {
    var Int.c: Int
        get() = this * 10
        set(v) {
            println("cset $v")
        }

    fun bump(x: Int): Int {
        x.c++
        ++x.c
        x.c += 2
        val a = x.c++
        return a + x.c
    }
}

fun twice(p: Int): Int {
    p.count++
    return p
}

fun main() {
    val s = 4
    s.count++
    ++s.count
    s.count += 2
    s.count--
    val a = s.count++
    val b = ++s.count
    println(a)
    println(b)
    println(4.count++)
    make().count++
    ++make().count
    make().count += 2
    val c = make().count++
    val d = ++make().count
    println(c + d)
    (s + 1).count++
    top.count++
    println(twice(7))
    s.twice++
    ++s.twice
    s.twice += 2
    println(s.bump())
    println(Holder().bump(4))
    println(K().bump(3))
    var t = 4
    t.count += 2
    t.count++
    val r = 3
    run { r.count++ }
    run { r.count += 1 }
    listOf(1).forEach { r.count++ }
    listOf(1).forEach { ++r.count }
    println(t.count)
}
