// An array read, a set and an extension call on a property of a type parameter read as `IntArray` (`Box<IntArray>.value`,
// erased to `Object`): each receiver is cast to the array first.
class Box<T>(var value: T)

fun main() {
    val arr = Box(intArrayOf(1, 2))
    arr.value[1] = 7
    println(arr.value.sum())
    println(arr.value[0])
}
