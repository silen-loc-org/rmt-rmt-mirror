fun fNumber(i: Int) { println(i as Number) }
fun fAny(i: Int) { println(i as Any) }
fun fComparable(i: Int) { println(i as Comparable<Int>) }
fun fIntNullable(i: Int) { println(i as Int?) }
fun fSafeString(i: Int) { println(i as? String) }
fun fLongNumber(l: Long) { println(l as Number) }
fun fDoubleComparable(d: Double) { println(d as Comparable<Double>) }
fun fCharAny(c: Char) { println(c as Any) }
fun fBoolAny(b: Boolean) { println(b as Any) }
fun fValAny(i: Int) { val x: Any = i as Any; println(x) }
fun fTake(a: Any) { println(a) }
fun fArgAny(i: Int) { fTake(i as Any) }
fun fComputedNumber(i: Int) { println((i + 1) as Number) }
fun fComputedAny(i: Int) { println((i + 1) as Any) }
fun fComputedComparable(i: Int) { println((i + 1) as Comparable<Int>) }
fun fNumberNullable(i: Int) { println(i as Number?) }
fun fAnyNullable(i: Int) { println(i as Any?) }
fun fComparableNullable(i: Int) { println(i as Comparable<Int>?) }
fun fValLocal(i: Int) { val j = i + 1; println(j as Number) }
fun fValCopy(i: Int) { val j = i; println(j as Number) }
fun fVarLocal(i: Int) { var j = i; println(j as Number) }
fun fCallResult(): Int = 3
fun fCall() { println(fCallResult() as Number) }
fun fSafeComputedString(i: Int) { println((i + 1) as? String) }
fun fSafeComputedNumber(i: Int) { println((i + 1) as? Number) }
fun fSafeSerializable(i: Int) { println(i as? java.io.Serializable) }
fun fSafeCharNumber(c: Char) { println(c as? Number) }
fun fSafeIntNullable(i: Int) { println(i as? Int?) }

fun main() {
    fNumber(3)
    fAny(3)
    fComparable(3)
    fIntNullable(3)
    fSafeString(3)
    fLongNumber(3L)
    fDoubleComparable(3.0)
    fCharAny('c')
    fBoolAny(true)
    fValAny(3)
    fArgAny(3)
    fComputedNumber(3)
    fComputedAny(3)
    fComputedComparable(3)
    fNumberNullable(3)
    fAnyNullable(3)
    fComparableNullable(3)
    fValLocal(3)
    fValCopy(3)
    fVarLocal(3)
    fCall()
    fSafeComputedString(3)
    fSafeComputedNumber(3)
    fSafeSerializable(3)
    fSafeCharNumber('c')
    fSafeIntNullable(3)
}
