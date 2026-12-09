// An indexed compound assignment on a receiver that is a property read: the receiver is stored in a temporary and
// read again by the `get` and the `set`; a `var` index is copied too, a constant or a parameter is read in place. Row 15u36i1.
class H(var arr: IntArray)

class C {
    var arr = IntArray(2)
    val fixed = IntArray(2)
    fun f() { arr[0] += 9 }
    fun g() { this.arr[1] += 9 }
    fun h() { fixed[0] += 2 }
}

class G(var arr: LongArray)

var global = IntArray(2)

fun getH(): H = H(IntArray(2))

fun i1(h: H) { h.arr[0] += 9 }
fun i2(): Int { val h = H(intArrayOf(1, 2)); h.arr[0] += 9; println(h.arr[0]); return h.arr[0] }
fun i3(h: H, n: Int) { h.arr[n] += 9 }
fun i4(h: H) { h.arr[1] = h.arr[0] + 2 }
fun i5(h: H) { h.arr[0] -= 1 }
fun i6(h: H) { h.arr[0] *= 3 }
fun m6(h: H) { var n = 0; h.arr[n] += 9 }
fun m7(h: H, n: Int) { h.arr[n + 1] += 9 }
fun m8() { getH().arr[0] += 9 }
fun m10() { global[0] += 9 }
fun m11(h: H) { val a = h.arr; a[0] += 9 }
fun m1() { var a = IntArray(2); a[0] += 9 }
fun m5(a: IntArray) { a[0] += 9 }
fun longs(g: G, n: Int) { g.arr[n] += 9L }

fun main() {
    val h = H(IntArray(2))
    i1(h)
    println(i2())
    i3(h, 1)
    i4(h)
    i5(h)
    i6(h)
    m6(h)
    m7(h, 0)
    m8()
    m10()
    m11(h)
    m1()
    m5(IntArray(2))
    longs(G(LongArray(3)), 2)
    val c = C()
    c.f()
    c.g()
    c.h()
    println(h.arr.toList())
    println(c.arr.toList())
    println(c.fixed.toList())
}
