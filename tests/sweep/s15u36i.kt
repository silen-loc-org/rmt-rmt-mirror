// An indexed compound assignment on a property of a type parameter read as an array (`arr.value[0] += 9` of `Box<IntArray>`):
// the erased property is cast to the array, and the temporary of the receiver is typed as the array. Row 15u36i.
class Box<T>(var value: T)

fun e1(arr: Box<IntArray>) { arr.value[0] += 9 }
fun e2(): Int { val arr = Box(intArrayOf(1, 2)); arr.value[0] += 9; println(arr.value.sum()); return arr.value[0] }
fun e3(arr: Box<LongArray>, n: Int) { arr.value[n] += 9L }
fun e4(arr: Box<IntArray>) { val a = arr.value; a[0] = 1 }
fun e5(arr: Box<IntArray>) { val a = arr.value; println(a[0]) }
fun e6(arr: Box<IntArray>) { println(arr.value[0]) }

fun main() {
    val arr = Box(intArrayOf(1, 2))
    e1(arr)
    println(e2())
    e3(Box(LongArray(2)), 1)
    e4(arr)
    e5(arr)
    e6(arr)
    println(arr.value.toList())
}
