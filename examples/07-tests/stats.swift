// tests live next to the code they check (XCTest)
import XCTest

func clamp(_ value: Int, _ low: Int, _ high: Int) -> Int {
    guard value >= low else { return low }
    guard value <= high else { return high }
    return value
}

func mean(_ values: [Double]) -> Double? {
    guard !values.isEmpty else { return nil }
    return values.reduce(0, +) / Double(values.count)
}

final class StatsTests: XCTestCase {
    func testClampKeepsValuesInsideTheRange() {
        XCTAssertEqual(clamp(5, 0, 10), 5)
        XCTAssertEqual(clamp(-3, 0, 10), 0)
        XCTAssertEqual(clamp(42, 0, 10), 10)
    }

    func testMeanOfNoValuesIsNothing() {
        XCTAssertNil(mean([]))
    }

    func testMeanOfValues() {
        XCTAssertEqual(mean([1, 2, 6]), 3)
    }
}
